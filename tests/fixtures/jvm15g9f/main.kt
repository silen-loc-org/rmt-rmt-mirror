package p

const val V = "v1"

interface Msg {
    val method: String
    val version: String

    companion object {
        @JvmStatic
        @JvmOverloads
        @JvmName("create")
        operator fun invoke(method: String, uri: Int, version: String = V): Msg =
            Mem(method, version)

        @JvmStatic
        @JvmOverloads
        @JvmName("create")
        operator fun invoke(method: String, uri: String, version: String = V): Msg =
            Msg(method, uri.length, version)

        operator fun invoke(method: String, template: Long, version: String = V): Msg =
            Msg(method, template.toInt(), version)
    }
}

class Mem(override val method: String, override val version: String) : Msg

class Holder(val n: Int) {
    companion object {
        @JvmStatic
        @JvmName("create")
        operator fun invoke(body: String, length: Long? = null): Holder = Holder(body.length + (length ?: 0L).toInt())
    }
}

fun use(): String {
    val a = Msg("GET", 1)
    val b = Msg("GET", "u")
    val c = Msg("GET", 2L)
    val h = Holder("x")
    return a.version + b.method + c.version + h.n
}
