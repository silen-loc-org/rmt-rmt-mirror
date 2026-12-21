interface Greeter {
    fun greet(name: String): String
}

interface Closer {
    fun close(): String
}

object Settings {
    var theme = "light"
    val version = 2
    private var opens = 0

    init {
        println("settings loaded")
    }

    fun open(): Int {
        opens++
        return opens
    }
}

class Session(private val id: Int) {
    private val log = ArrayList<String>()

    fun asGreeter(prefix: String): Greeter = object : Greeter {
        var calls = 0

        override fun greet(name: String): String {
            calls++
            log.add("greet#$calls")
            return "$prefix $name (session $id)"
        }
    }

    fun closer(): Closer {
        val reason = "done"
        return object : Closer {
            override fun close(): String = "closed $id: $reason, ${log.size} entries"
        }
    }

    fun logText(): String = log.joinToString(";")
}

fun main() {
    val session = Session(7)
    val greeter = session.asGreeter("Hi")
    println(greeter.greet("Ann"))
    println(greeter.greet("Bo"))
    println(session.logText())
    val closer = session.closer()
    println(closer.close())
    println(Settings.theme)
    Settings.theme = "dark"
    println("${Settings.theme} v${Settings.version}")
    println(Settings.open() + Settings.open())

    val shout = object : Greeter {
        override fun greet(name: String): String = name.uppercase() + "!"
    }
    val people = listOf("ann", "bo")
    println(people.map { shout.greet(it) })

    val pair = object {
        val left = 1
        val right = "r"
        fun show() = "$left$right"
    }
    println(pair.show())
    println(pair.left + 1)

    val greeters: List<Greeter> = listOf(shout, session.asGreeter("Yo"))
    for (g in greeters) println(g.greet("Cy"))
}
