// lateinit and lazy: isInitialized checks, one-time initialization, and lazy with side effects.
class Session {
    lateinit var user: String
    lateinit var token: StringBuilder

    fun login(name: String) {
        user = name
        token = StringBuilder("tok-").append(name.length)
    }

    fun status(): String = if (::user.isInitialized) "user=$user" else "anonymous"

    val summary: String by lazy {
        println("computing summary")
        "summary for ${user.uppercase()}"
    }
}

class Config {
    val port: Int by lazy { System.getProperty("rmt.sweep.port")?.toInt() ?: 8080 }
    val hosts: List<String> by lazy { listOf("a", "b").map { it + "." + port } }
}

fun main() {
    val s = Session()
    println(s.status())
    s.login("maria")
    println(s.status())
    println(s.token)
    println(s.summary)
    println(s.summary.length)
    val c = Config()
    println(c.port)
    println(c.hosts)
    val numbers by lazy { (1..5).map { it * it } }
    println("before")
    println(numbers.sum())
    println(numbers.size)
    val lazyNull: String? by lazy { null }
    println(lazyNull ?: "null value")
    val fresh = Session()
    try {
        println(fresh.user)
    } catch (e: UninitializedPropertyAccessException) {
        println("uninitialized: ${e.message}")
    }
    val pair = lazy { "computed once" }
    println(pair.isInitialized())
    println(pair.value)
    println(pair.isInitialized())
}
