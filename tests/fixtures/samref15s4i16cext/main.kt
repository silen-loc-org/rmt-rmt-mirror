fun String.ext() { println("ext") }

fun main() {
    val t = Thread("abc"::ext)
    t.start()
    t.join()
}
