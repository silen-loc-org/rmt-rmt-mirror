class Box<T>(val type: Class<T>, val f: (String) -> T) {
    companion object {
        inline operator fun <reified T> invoke(noinline f: (String) -> T) = Box(T::class.java, f)
    }
}

fun regex(pattern: String) = pattern.toRegex().run { Box { s: String -> matchEntire(s)?.value!! } }

fun main() {
    println(regex("a+").type)
}
