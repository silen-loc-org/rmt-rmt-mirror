@JvmInline
value class Id(val raw: Int)

class Registry {
    val byType = LinkedHashMap<String, MutableList<Any>>()

    inline fun <reified T : Any> register(x: T) {
        val key = T::class.simpleName ?: "anon"
        byType.getOrPut(key) { ArrayList() }.add(x)
    }
}

fun main() {
    val reg = Registry()
    reg.register(Id(10))
    println(reg.byType["Id"])
}
