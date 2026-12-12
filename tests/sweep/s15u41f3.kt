fun a1() = listOf({ 1 }, { "a" })
fun a2() = listOf(1, "a")
fun a3() = listOf({ 1 }, { 2L })
fun a4() = listOf(1, 2.0)
fun a5(c: Boolean) = if (c) { { 1 } } else { { "a" } }
fun a6() = listOf({ 1 }, { "a" }, { 2.0 })

fun main() {
    for (f in listOf<() -> Any>({ a1()[0]() }, { a1()[1]() })) println(f())
    println(a1().map { it() })
    println(a2())
    println(a3().map { it() })
    println(a4())
    println(a5(true)())
    println(a5(false)())
    println(a6().map { it() })
}
