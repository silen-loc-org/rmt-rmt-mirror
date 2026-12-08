class Req(val s: String)
class Res(val s: String)

class Ex {
    fun close() {}
    fun send(code: Int) {}
}

class H(private val handler: (Req) -> Res) {
    fun toReq(): Req? = Req("a")

    fun handleA(): Res {
        return toReq()?.let(handler) ?: Res("n")
    }

    fun handle(exchange: Ex) {
        with(exchange) {
            try {
                println(toReq()?.let(handler) ?: Res("x"))
            } catch (e: Exception) {
                sendResponseHeaders(500, -1)
            } finally {
                close()
            }
        }
    }

    fun Ex.sendResponseHeaders(code: Int, len: Int) {}
}

fun main() {
    H { Res(it.s) }.handle(Ex())
}
