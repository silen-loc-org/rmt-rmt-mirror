// Platform values passed for the second type argument of a two-argument receiver: a library `MutableMap` and a
// Kotlin-declared `Slots<K, V>`, with the key and the value in both positions.
class Login

class Slots<K, V> {
    var key: K? = null
    var value: V? = null

    fun put(k: K, v: V) {
        key = k
        value = v
    }
}

fun main() {
    val map = mutableMapOf<String, String>()
    map.put("a", Login::class.java.name)
    map.put(Login::class.java.simpleName, "b")
    println(map)
    val slots: Slots<String, String> = Slots()
    slots.put(Login::class.java.simpleName, Login::class.java.name)
    println(slots.key)
    println(slots.value)
    val pairs: MutableMap<String, String> = HashMap()
    pairs.put("c", Login::class.java.name)
    println(pairs)
}
