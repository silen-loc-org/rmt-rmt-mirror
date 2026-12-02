import java.util.concurrent.CopyOnWriteArrayList

class Rec {
    private val received = CopyOnWriteArrayList<String>()
    private val map: MutableMap<String, String> = mutableMapOf()

    fun add(p1: String) {
        received += p1
    }

    fun put(key: String, value: String) {
        map[key.lowercase()] = value
    }

    fun upper(c: Char): Char = c.uppercaseChar()

    fun digit(c: Char): Boolean = c.isDigit()

    open class Base {
        open val name: String = "base"
    }
}

fun main() {
    Rec().add("x")
    Rec().put("A", "b")
    println(Rec().upper('a'))
    println(Rec().digit('1'))
    println(Rec.Base().name)
}
