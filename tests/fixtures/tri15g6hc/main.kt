fun main() {
    val body = object : Runnable {
        override fun run() {
            println("b")
        }
    }
    body.run()
}
