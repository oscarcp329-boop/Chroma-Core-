;; Plasma Gradient – example CHROMA CORE effect plugin (Plugin API v1).
;; Triangle-wave blend between colour 1 and colour 2 travelling along the strip.
(module
  (memory (export "memory") 1)
  (global $n (mut i32) (i32.const 0))

  ;; Called whenever the LED count changes. Returns the RGB output buffer.
  (func (export "cc_init") (param $count i32) (result i32)
    (global.set $n (local.get $count))
    (i32.const 1024))

  (func $chan (param $c i32) (param $shift i32) (result f32)
    (f32.convert_i32_u (i32.and (i32.shr_u (local.get $c) (local.get $shift)) (i32.const 255))))

  (func $mix (param $a f32) (param $b f32) (param $t f32) (result i32)
    (i32.trunc_sat_f32_u (f32.add (local.get $a) (f32.mul (f32.sub (local.get $b) (local.get $a)) (local.get $t)))))

  (func (export "cc_render")
    (param $time f64) (param $dt f32) (param $speed f32) (param $intensity f32) (param $size f32)
    (param $c0 i32) (param $c1 i32)
    (local $i i32) (local $f f32) (local $tri f32) (local $p i32) (local $shift f32) (local $scale f32)
    (local.set $shift (f32.mul (f32.demote_f64 (local.get $time)) (f32.div (local.get $speed) (f32.const 50))))
    ;; size 0..100 -> 0.5..3 repetitions across the strip
    (local.set $scale (f32.add (f32.const 0.5) (f32.div (local.get $size) (f32.const 40))))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (global.get $n)))
        (local.set $f (f32.add
          (f32.mul (f32.div (f32.convert_i32_u (local.get $i)) (f32.convert_i32_u (global.get $n))) (local.get $scale))
          (local.get $shift)))
        (local.set $f (f32.sub (local.get $f) (f32.floor (local.get $f))))
        (local.set $tri (f32.abs (f32.sub (f32.mul (local.get $f) (f32.const 2)) (f32.const 1))))
        (local.set $p (i32.add (i32.const 1024) (i32.mul (local.get $i) (i32.const 3))))
        (i32.store8 (local.get $p)
          (call $mix (call $chan (local.get $c0) (i32.const 16)) (call $chan (local.get $c1) (i32.const 16)) (local.get $tri)))
        (i32.store8 offset=1 (local.get $p)
          (call $mix (call $chan (local.get $c0) (i32.const 8)) (call $chan (local.get $c1) (i32.const 8)) (local.get $tri)))
        (i32.store8 offset=2 (local.get $p)
          (call $mix (call $chan (local.get $c0) (i32.const 0)) (call $chan (local.get $c1) (i32.const 0)) (local.get $tri)))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next))))
)
