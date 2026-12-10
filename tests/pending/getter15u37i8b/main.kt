val listeners = ArrayList<(String) -> Int>()
inline fun listen(crossinline l: (String) -> Int) {
    val f: (String) -> Int = { s -> l(s) }
    listeners.add(f)
}
fun main() {
    listen { it.length + 1 }
    println(listeners[0]("abc"))
}
