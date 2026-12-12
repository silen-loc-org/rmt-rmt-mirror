fun a1() = listOf({ "a" }, { 1 }, { 2.0 })
fun a2() = listOf({ 1 }, { 2L }, { "a" })
fun a3() = listOf({ 1 }, { 2 }, { 3L })
fun a4() = listOf({ 1 }, { 2.0 }, { 3 })
fun a5() = listOf({ "a" }, { "b" }, { "c" }, { "d" })
fun a6() = listOf({ 1 }, { "a" }, { "b" }, { "c" }, { "d" })
fun a7() = listOf({ 1 }, { 2.0 }, { 3.0 }, { 4 })
fun a8() = listOf({ 1 }, { 2 }, { 3 }, { 4.0 })

fun main() {
    println(a1().map { it() })
    println(a2().map { it() })
    println(a3().map { it() })
    println(a4().map { it() })
    println(a5().map { it() })
    println(a6().map { it() })
    println(a7().map { it() })
    println(a8().map { it() })
}
