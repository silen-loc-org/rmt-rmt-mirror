class Ctx {
    private val objects = mutableMapOf<String, Any>()

    operator fun set(key: String, value: Any?) {
        value?.let { objects[key] = value } ?: objects.remove(key)
    }

    fun size(): Int = objects.size
}

fun main() {
    val c = Ctx()
    c["a"] = 1
    c["b"] = 2
    c["a"] = null
    println(c.size())
}
