fun f1() = listOf({ 1 }, { "a" })
fun f2() = listOf(1, "a")
fun f3() = listOf({ 1 }, { 2L })
fun f5(c: Boolean) = if (c) { { 1 } } else { { "a" } }
fun f7() = listOf(1, 2.0)

fun main() {
    println(f1())
    println(f2())
    println(f3())
    println(f5(true))
    println(f7())
}
