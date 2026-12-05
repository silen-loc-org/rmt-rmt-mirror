class Setter<T>(val setFn: (String, List<String>, T) -> T) {
    companion object {
        operator fun <T> invoke(setFn: (String, List<String>, T) -> T): Setter<T> = Setter(setFn)
    }
}

inline fun <reified T> setter(crossinline setFn: String.(T) -> T) =
    Setter.invoke<T> { _, values, target -> values.fold(target) { msg, next -> next.setFn(msg) } }

interface Foo {
    fun g(): Int
}

fun f(s: String): Foo = object : Foo {
    override fun g() = listOf(1).map { it + s.length }.size
}

fun main() {
    println(f("ab").g())
}
