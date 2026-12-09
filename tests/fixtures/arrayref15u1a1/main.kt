// `Array(n, ::f)` with a private top-level function of one `Int`, and `Array(n, Int::f)` with an extension of `Int`
// without parameters: kotlinc calls the function directly on the index (the extension takes the index as its receiver).
// A library function and an `inline` one are not lowered yet (row 15u1a1).
private fun ii(i: Int): Int = i + 1

fun Int.twice(): Int = this * 2

fun privateInit(): Int {
    val a = Array(3, ::ii)
    return a[2]
}

fun extensionInit(): Int {
    val a = Array(3, Int::twice)
    return a[2]
}

fun main() {
    println(privateInit())
    println(extensionInit())
}
