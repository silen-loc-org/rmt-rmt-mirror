fun run2() { println("run") }

fun main() {
    val t = Thread(::run2)
    val u = Thread(::run2)
    t.start()
    u.start()
    t.join()
    u.join()
}
