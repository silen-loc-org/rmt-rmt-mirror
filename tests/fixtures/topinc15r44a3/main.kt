// A top-level `var` of another file (`other.kt`) incremented here: its facade's `getTotal` and `setTotal`
// are called, and the postfix keeps the old value in a temporary.
fun main() {
    total++
    println(++total)
    println(total--)
    val y = total++
    println(y)
    println(total)
}
