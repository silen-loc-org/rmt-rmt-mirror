// Factories and constants: companion objects with factory methods and an invoke operator, a private
// constructor with validation, const val of several types, top-level constants used in templates, and
// a nested object used as a registry with state.
const val APP = "ledger"
const val VERSION_MAJOR = 2
const val VERSION_MINOR = 4
const val RATIO = 0.75
const val FLAG_ON = true

class Ticket private constructor(val id: Int, val title: String, val priority: Int) {
    companion object Factory {
        const val MAX_PRIORITY = 5
        private var next = 100
        val created: Int get() = next - 100

        fun create(title: String, priority: Int = 1): Ticket {
            require(priority in 1..MAX_PRIORITY) { "priority $priority out of range" }
            return Ticket(next++, title.trim(), priority)
        }

        operator fun invoke(vararg titles: String): List<Ticket> = titles.map { create(it) }

        fun urgent(t: Ticket): Boolean = t.priority >= MAX_PRIORITY - 1
    }

    override fun toString(): String = "#$id($title,p$priority)"
}

class Versioned(val name: String) {
    companion object {
        val label: String = "$APP $VERSION_MAJOR.$VERSION_MINOR"
        fun parse(text: String): Versioned? {
            val parts = text.split(" ")
            return if (parts.size == 2 && parts[1].isNotBlank()) Versioned(parts[1]) else null
        }
    }

    override fun toString(): String = "Versioned($name)"
}

object Registry {
    private val entries = LinkedHashMap<String, Int>()
    var lookups = 0
        private set

    fun register(name: String): Int {
        val id = entries.getOrPut(name) { entries.size + 1 }
        return id
    }

    fun lookup(name: String): Int? {
        lookups++
        return entries[name]
    }

    fun names(): List<String> = entries.keys.toList()
}

fun main() {
    val t1 = Ticket.create("  fix login ", 4)
    val t2 = Ticket.create("ship")
    println(t1)
    println(t2)
    println(Ticket.created)
    println(Ticket.create("y", 2).toString())
    val batch = Ticket.invoke("a", "b", "c")
    println(batch)
    println(Ticket.urgent(t1) to Ticket.urgent(t2))
    try {
        Ticket.create("bad", 9)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(Ticket.MAX_PRIORITY + VERSION_MINOR)
    println(Versioned.label)
    println(Versioned.parse("name ledger2"))
    println(Versioned.parse("broken"))
    println("ratio=$RATIO on=$FLAG_ON ${RATIO * 4}")
    println(Registry.register("alpha"))
    println(Registry.register("beta"))
    println(Registry.register("alpha"))
    println(Registry.lookup("beta"))
    println(Registry.lookup("gamma"))
    println(Registry.names())
    println(Registry.lookups)
}
