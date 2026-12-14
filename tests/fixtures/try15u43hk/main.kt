fun main() {
    println("start")
    try {
        throw IllegalStateException("boom")
    } finally {
        println("fin")
    }
}
