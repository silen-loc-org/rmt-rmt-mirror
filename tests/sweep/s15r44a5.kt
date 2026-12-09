// Companion objects with properties: vars read, written and incremented from outside and inside, private
// vars of the companion, computed getters, a supertype, and a @JvmField var.
interface Factory<T> {
    fun create(): T
}

class Item(val id: Int)

class Registry private constructor(val name: String) {
    companion object : Factory<Registry> {
        var created = 0
        private var lastId = 0
        val label: String = "reg"
        val nextId: Int get() = lastId + 1
        var scale: Long = 2L
        @JvmField
        var hits = 0

        override fun create(): Registry {
            created++
            lastId++
            hits += 2
            return Registry("r$lastId")
        }

        fun bump(): Int {
            lastId += 10
            return lastId
        }

        fun resetScale() {
            scale = 1L
            scale *= 3
        }
    }

    override fun toString(): String = "Registry($name)"
}

fun main() {
    println(Registry.label)
    println(Registry.created)
    val a = Registry.create()
    val b = Registry.create()
    println("$a $b")
    println(Registry.created)
    Registry.created++
    println(++Registry.created)
    val old = Registry.created--
    println("$old ${Registry.created}")
    println(Registry.nextId)
    println(Registry.bump())
    println(Registry.nextId)
    Registry.scale = 5L
    Registry.scale++
    println(Registry.scale)
    Registry.resetScale()
    println(Registry.scale)
    Registry.hits++
    Registry.hits += 3
    println(Registry.hits)
    val f: Factory<Registry> = Registry
    println(f.create())
    println(Registry.created)
}
