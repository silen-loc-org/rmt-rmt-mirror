object O {
    private fun List<String>.norm(): List<String> = map { it.trim() }
    private fun List<String>.pick(name: String): List<String> = filter { it == name }

    fun a(xs: List<String>, ys: List<String>, name: String): Boolean =
        xs.norm() == ys.pick(name)
            .norm()

    fun b(xs: List<String>, ys: List<String>, names: List<String>): Boolean =
        names.all { name ->
            xs.pick(name).norm() == ys.pick(name)
                .norm()
        }

    fun c(xs: List<String>, ys: List<String>, name: String): Boolean =
        xs == ys.pick(name)
            .norm()
}

fun main() {
    println(O.a(listOf("a"), listOf("a"), "a"))
    println(O.b(listOf("a"), listOf("a"), listOf("a")))
    println(O.c(listOf("a"), listOf("a"), "a"))
}
