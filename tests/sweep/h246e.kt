object Ledger {
    private val entries = mutableListOf<String>()

    var version: Int = 0
        private set

    fun record(msg: String) {
        entries += "$version:$msg"
        version++
    }

    fun dump(): String = entries.joinToString(";")

    fun clear() {
        entries.clear()
        version = 0
    }
}

class Bank(val name: String) {
    private var balance = 0L
    private val log = ArrayList<String>()

    inner class Account(val owner: String) {
        private var local = 0L

        fun deposit(amount: Long) {
            require(amount > 0) { "bad amount $amount" }
            balance += amount
            local += amount
            log.add("$owner+$amount")
            Ledger.record("dep $owner $amount")
        }

        fun withdraw(amount: Long): Boolean {
            if (local < amount) return false
            balance -= amount
            local -= amount
            log.add("$owner-$amount")
            Ledger.record("wd $owner $amount")
            return true
        }

        fun summary(): String = "$owner local=$local bank=$name:$balance"
    }

    class Auditor {
        fun audit(bank: Bank): String = "audit ${bank.name} entries=${bank.log.size}"
    }

    fun total(): Long = balance

    fun logLines(): List<String> = log.toList()
}

class Config private constructor(val host: String, val port: Int) {
    companion object {
        const val DEFAULT_PORT = 8080
        const val NAME = "cfg"
        private var created = 0

        @JvmStatic
        fun of(host: String): Config {
            created++
            return Config(host, DEFAULT_PORT)
        }

        @JvmStatic
        fun createdCount(): Int = created

        fun withPort(host: String, port: Int): Config {
            created++
            return Config(host, port)
        }
    }

    override fun toString(): String = "$NAME://$host:$port"
}

object Counter {
    val names = listOf("a", "b")
    private var hits = 0

    fun hit(): Int = ++hits
}

fun main() {
    val bank = Bank("First")
    val ann = bank.Account("ann")
    val bob = bank.Account("bob")
    ann.deposit(100)
    bob.deposit(40)
    println(ann.withdraw(30))
    println(bob.withdraw(50))
    println(ann.summary())
    println(bob.summary())
    println(bank.total())
    println(bank.logLines())
    println(Bank.Auditor().audit(bank))
    println(Ledger.version)
    println(Ledger.dump())
    Ledger.clear()
    println(Ledger.version)
    println(runCatching { ann.deposit(0) }.exceptionOrNull()?.message)

    println(Config.of("localhost"))
    println(Config.withPort("example.org", 443))
    println(Config.DEFAULT_PORT + 1)
    println(Config.createdCount())
    println(Config.NAME.length)

    println(Counter.names)
    println(Counter.hit() + Counter.hit() * 10)
    println(Counter === Counter)
    println(Counter.hit())
}
