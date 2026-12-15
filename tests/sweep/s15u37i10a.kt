// Platform values (Java getters) passed to `MutableList<String>.add`, and a reified inline function that returns
// a platform value of its class: kotlinc checks the value under its getter's text, and casts the inline return.
sealed interface Event

class Login : Event

class Logout : Event

class Bus {
    val names = mutableListOf<String>()

    inline fun <reified E : Event> record(): String {
        names.add(E::class.java.simpleName)
        return E::class.java.simpleName
    }
}

fun take(s: String): Int = s.length

fun main() {
    val names = mutableListOf<String>()
    val c: Class<Login> = Login::class.java
    names.add(Login::class.java.name)
    names.add(Login::class.java.simpleName)
    names.add(c.name)
    names.add(c.getName())
    println(take(c.name))
    val bus = Bus()
    println(bus.record<Login>())
    println(bus.record<Logout>())
    println(names)
    println(bus.names)
}
