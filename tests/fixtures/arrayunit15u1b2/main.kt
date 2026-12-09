// `Array(n) { println(it); println(it) }`: a `Unit` element whose init is a block of `println` and `print` calls only.
// kotlinc marks the line again before each statement that follows a `println` (the line forgets it), and at the
// increment, as the block's last statement is a `println`. Derived from kotlinc output. A block that declares a local is
// not lowered yet (row 15u1b2).
fun twice(): Int {
    val a = Array(2) { println(it); println(it) }
    return a.size
}

fun thrice(): Int {
    val a = Array(3) { print(it); print(it + 1); println(it) }
    return a.size
}

fun main() {
    println(twice())
    println(thrice())
}
