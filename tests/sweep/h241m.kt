class Connection(val host: String, val port: Int = 8080, val secure: Boolean = false, val retries: Int = 3) {
    lateinit var session: String
    val endpoint: String by lazy {
        println("building endpoint for $host")
        "${if (secure) "https" else "http"}://$host:$port"
    }
    private val events = mutableListOf<String>()

    init {
        events.add("created $host")
        require(port in 1..65535) { "bad port $port" }
    }

    constructor(url: String) : this(url.substringBefore(':'), url.substringAfter(':').toInt())

    fun open(user: String = "guest", vararg flags: String): String {
        session = "$user@$host"
        events.add("open $session flags=${flags.size}")
        return session
    }

    fun events(): List<String> = events
}

fun format(value: Int, width: Int = 6, pad: Char = ' ', suffix: String = ""): String {
    val digits = value.toString().padStart(width, pad)
    return digits + suffix
}

fun sumOfAll(vararg values: Int): Int {
    var total = 0
    for (v in values) total += v
    return total
}

fun joinWith(sep: String, vararg parts: String): String = parts.joinToString(sep)

fun main() {
    val c = Connection("example.org", secure = true)
    println("before lazy")
    println(c.endpoint)
    println(c.endpoint)
    println(c.open())
    println(c.open(user = "root", "a", "b"))
    println(c.session)

    val fromUrl = Connection("internal:9000")
    println(fromUrl.endpoint)
    println(fromUrl.retries)

    println(format(42))
    println(format(7, pad = '0'))
    println(format(3, suffix = " px", width = 4))
    println(format(width = 2, value = 99))

    println(sumOfAll())
    println(sumOfAll(1, 2, 3))
    val arr = intArrayOf(10, 20)
    println(sumOfAll(*arr, 5))
    println(joinWith("-", "a", "b", "c"))
    println(joinWith("/"))

    try {
        Connection("x", 0)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(c.events().size)
}
