package p
class H(val routes: List<String>)
class S(val r: String, val h: Any)
fun m(r: String, x: String) = r + x
fun rp(vararg hostToHandler: Pair<String, Any>, x: String): List<Any> =
    listOf(
        hostToHandler.flatMap { (host, handler) ->
            when (handler) {
                is H -> handler.routes.map { m(it, host) }
                else -> listOf(S(m(x, host), handler))
            }
        }
    )
class Holder(val all: List<Any>)
fun hold(vararg hostToHandler: Pair<String, Any>, x: String): Holder =
    Holder(
        hostToHandler.flatMap { (host, handler) ->
            when (handler) {
                is H -> handler.routes.map { m(it, host) }
                else -> listOf(S(m(x, host), handler))
            }
        }
    )
