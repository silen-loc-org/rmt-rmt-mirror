var counter: Int = 0

fun main() {
    val r = ::counter
    println(r.get())
    r.set(5)
    println(counter)
}
