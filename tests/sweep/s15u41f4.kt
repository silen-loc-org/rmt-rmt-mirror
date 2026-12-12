fun a() = listOf({ 1 }, { null })

fun b() = listOf({ "a" }, { null })

fun c() = listOf({ null }, { 1L })

fun main() {
    println(a()[0]())
    println(a()[1]())
    println(b()[0]())
    println(b()[1]())
    println(c()[0]())
    println(c()[1]())
}
