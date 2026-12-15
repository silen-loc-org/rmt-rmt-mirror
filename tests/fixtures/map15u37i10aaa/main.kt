class Login

class Store<K, V> {
    var last: V? = null

    fun put(key: K, value: V) {
        last = value
    }
}

fun main() {
    val map = mutableMapOf<String, String>()
    map.put("a", Login::class.java.name)
    map.put(Login::class.java.simpleName, "b")
    val store: Store<String, String> = Store()
    store.put("c", Login::class.java.name)
    println(map)
    println(store.last)
}
