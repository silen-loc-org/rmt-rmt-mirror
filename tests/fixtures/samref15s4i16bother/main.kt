fun run2() { println("run") }

fun other() {
    Thread(::run2).start()
}

fun main() {
    val t = Thread(::run2)
    t.start()
    t.join()
    other()
}
