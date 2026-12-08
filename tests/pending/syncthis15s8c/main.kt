import java.util.concurrent.atomic.AtomicReference

data class Creds(val s: String)

fun interface Refresh {
    fun get(x: Creds?): Creds?
}

fun make(grace: String, refreshFn: Refresh): () -> Creds? = object : () -> Creds? {
    private val stored = AtomicReference<Creds>(null)

    override fun invoke(): Creds? = refresh()

    private fun refresh() = synchronized(this) {
        val current = stored.get()
        if (current != null && current.s.length > grace.length) current
        else refreshFn.get(current).also(stored::set)
    }
}

fun main() {
    println(make("ab", Refresh { it ?: Creds("x") })())
}
