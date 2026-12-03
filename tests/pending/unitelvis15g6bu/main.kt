class Ctx {
    private val objects: MutableMap<String, Any> = mutableMapOf()

    fun set(key: String, value: Any?) {
        value?.let { objects[key] = value } ?: objects.remove(key)
    }

    fun size() = objects.size
}

fun main() {
    val c = Ctx()
    c.set("a", 1)
    c.set("a", null)
    println(c.size())
}
