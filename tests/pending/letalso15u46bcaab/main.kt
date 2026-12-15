fun a() {
    println(5.let { it + 1L })
}

fun c() {
    println(5.also { }.let { it + 2L })
}

fun d() {
    println(5.let { it + 1 })
}

fun main() {
    a()
    c()
    d()
}
