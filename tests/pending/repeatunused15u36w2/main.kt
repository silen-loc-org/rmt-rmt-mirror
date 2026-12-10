// Row 15u36w2: kotlinc does not load an unused `_` lambda parameter of an inlined `repeat`; rmt writes `iload_2; pop` before the body.
// Derived from kotlinc output (probe `Pj`).
fun step() { println("s") }
fun main() {
    repeat(2) { _ -> step() }
}
