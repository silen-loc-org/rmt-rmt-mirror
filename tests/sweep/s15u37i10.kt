// Class literals and empty arrays of a reified `E : Event` in an inline member: the erasure is the bound.
sealed interface Event {
    val at: Int
}

data class Login(val user: String, override val at: Int) : Event

data class Logout(val user: String, override val at: Int) : Event

class Bus {
    val names = mutableListOf<String>()

    inline fun <reified E : Event> label(): String = E::class.java.name

    inline fun <reified E : Event> kname(): String = E::class.simpleName ?: "none"

    inline fun <reified E : Event> arr(): Int {
        val a = arrayOf<E>()
        return a.size
    }

    inline fun <reified E : Event> record(): String {
        names.add(E::class.java.simpleName)
        return E::class.java.simpleName
    }
}

fun main() {
    val bus = Bus()
    println(bus.label<Login>())
    println(bus.label<Logout>())
    println(bus.kname<Login>())
    println(bus.arr<Login>())
    println(bus.arr<Logout>())
    println(bus.record<Logout>())
    println(bus.names)
}
