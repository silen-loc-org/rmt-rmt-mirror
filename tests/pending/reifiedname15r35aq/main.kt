inline fun <reified R> cls(): Class<*> = R::class.java

enum class Mode { A, B }

inline fun <reified E : Enum<E>> pick(n: String): E = enumValueOf<E>(n)

fun main() {
    println(cls<String>())
    println(pick<Mode>("B"))
}
