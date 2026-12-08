import java.util.concurrent.ConcurrentHashMap

data class Key(val name: String, val path: String)

class Store {
    private val storage = ConcurrentHashMap<Key, String>()

    fun put(name: String) {
        storage[Key(name, "/")] = name
    }

    fun remove(name: String) {
        storage.keys.removeIf { it.name == name }
    }

    fun size(): Int = storage.keys.size
}

fun main() {
    val s = Store()
    s.put("a")
    s.remove("a")
    println(s.size())
}
