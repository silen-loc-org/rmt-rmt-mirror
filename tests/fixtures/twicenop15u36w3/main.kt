// Row 15u36w3: in an inline `twice(a: () -> Unit) { a(); a() }` called as `twice { step() }`, kotlinc writes one `nop` at the
// second call's end; rmt writes two extra `nop`s before the first `invoke`. Derived from kotlinc output (probe `Pe`).
inline fun twice(a: () -> Unit) { a(); a() }
fun step() { println("s") }
fun main() {
    twice { step() }
}
