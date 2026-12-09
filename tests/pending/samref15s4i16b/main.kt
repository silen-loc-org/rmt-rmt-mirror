fun run2() { println("run") }

fun main() {
    val t = Thread(::run2)
    t.start()
    t.join()
}
