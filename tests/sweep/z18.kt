// `private set` on a Long and a String, lateinit var checked with isInitialized, lateinit read from a method.
class Account(initial: Long) {
    var balance: Long = initial
        private set
    var owner: String = ""
        private set
    lateinit var audit: StringBuilder
    private var ops = 0

    fun deposit(n: Long) {
        balance += n
        ops++
        if (::audit.isInitialized) audit.append("+$n;")
    }

    fun withdraw(n: Long): Boolean {
        if (n > balance) return false
        balance -= n
        ops++
        audit.append("-$n;")
        return true
    }

    fun setOwner(name: String) {
        owner = name.uppercase()
    }

    fun opCount(): Int = ops
}

class Config {
    lateinit var name: String
    lateinit var size: String

    fun ready(): Boolean = ::name.isInitialized && ::size.isInitialized
}

fun main() {
    val a = Account(100L)
    a.deposit(25L)
    println(a.balance)
    a.audit = StringBuilder()
    println(a.withdraw(500L))
    println(a.withdraw(60L))
    a.deposit(5)
    println(a.audit)
    a.setOwner("ann")
    println(a.owner + " " + a.opCount())
    val c = Config()
    println(c.ready())
    c.name = "x"
    c.size = "big"
    println(c.ready() && c.size.length == 3)
}
