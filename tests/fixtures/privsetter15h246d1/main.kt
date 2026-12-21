class Bank {
    private var balance = 0L
    private var name = "n"

    inner class Account {
        fun run(a: Long) {
            val f = { balance += a }
            f()
        }

        fun rename(s: String) {
            name = s
        }

        fun peek(): Long = balance
    }

    fun show(): String = "$balance $name"
}

fun main() {
    val b = Bank()
    val acc = b.Account()
    acc.run(3L)
    acc.rename("x")
    println(acc.peek())
    println(b.show())
}
