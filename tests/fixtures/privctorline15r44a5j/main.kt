class Account private constructor(val owner: String, initial: Long) {
    val balance: Long = initial

    companion object {
        fun open(owner: String, initial: Long): Account {
            return Account(owner, minOf(initial, 1000L))
        }

        fun plain(owner: String): Account = Account(owner, 5L)
    }
}

fun main() {
    println(Account.open("a", 2000L).balance)
    println(Account.plain("b").owner)
}
