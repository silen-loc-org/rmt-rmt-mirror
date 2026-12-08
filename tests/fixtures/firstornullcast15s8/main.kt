class Cached(val name: String) {
    fun matches(other: String): Boolean = name == other
}

interface Storage {
    fun retrieve(key: String): List<Cached>
}

class Executor(private val storage: Storage) {
    fun execute(key: String): String {
        val cached = storage.retrieve(key).firstOrNull { it.matches(key) }
        return if (cached == null) miss(key) else hit(cached)
    }

    private fun miss(key: String): String = "miss $key"

    private fun hit(cached: Cached): String = "hit ${cached.name}"
}

fun main() {
    val storage = object : Storage {
        override fun retrieve(key: String): List<Cached> = listOf(Cached("a"), Cached("b"))
    }
    println(Executor(storage).execute("b"))
    println(Executor(storage).execute("c"))
}
