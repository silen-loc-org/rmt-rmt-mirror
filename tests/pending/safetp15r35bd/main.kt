fun <T : Any> pick(value: Any?): T? = value as? T

fun <T : Any> required(value: Any?): T = pick<T>(value) ?: throw IllegalStateException("missing")

fun main() {
    println(pick<String>("a"))
    println(pick<String>(3))
    println(required<String>("b"))
}
