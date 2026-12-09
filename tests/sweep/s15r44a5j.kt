// Row 15r44a5j: a private constructor called from the companion, with an inline call as the last argument
// (its line is written after the marker) and with plain arguments.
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
    println(Account.open("b", 7L).balance)
    println(Account.plain("c").owner)
}
