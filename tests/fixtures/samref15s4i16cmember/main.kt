class C {
    fun m() { println("m") }
}

fun main() {
    val c = C()
    val t = Thread(c::m)
    t.start()
    t.join()
}
