import java.util.concurrent.atomic.AtomicReference

class Cred(val credentials: String, val expiry: Int)

class Provider {
    private val stored = AtomicReference<Cred>(null)

    fun get(): String? = (stored.get()
        ?: refresh())?.credentials

    private fun refresh(): Cred? = Cred("a", 1)
}

fun main() {
    println(Provider().get())
}
