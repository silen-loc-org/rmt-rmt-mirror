fun a() {
    println(5.let { it + 1L })
}

fun b() {
    val x = 5.let { it + 1L }
    println(x)
}

fun c() {
    println(5.also { }.let { it + 2L })
}

fun d() {
    println(5.let { it + 1 })
}

fun main() {
    a()
    b()
    c()
    d()
}
