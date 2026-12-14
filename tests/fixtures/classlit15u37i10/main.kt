sealed interface Event {
    val at: Int
}

data class Login(val user: String, override val at: Int) : Event

class Bus {
    inline fun <reified E : Event> subscribe(): String = E::class.java.name

    inline fun <reified E : Event> kname(): String = E::class.simpleName ?: "none"

    inline fun <reified E : Event> arr(): Int {
        val a = arrayOf<E>()
        return a.size
    }
}

fun main() {
    val bus = Bus()
    println(bus.subscribe<Login>())
    println(bus.kname<Login>())
    println(bus.arr<Login>())
}
