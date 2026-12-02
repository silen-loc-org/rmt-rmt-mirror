class Response(val status: Int)

fun tap(next: (String) -> Response, fn: (Response) -> Unit): (String) -> Response = {
    next(it).let {
        fn(it)
        it
    }
}

fun gzip(next: (String) -> Response, accept: String?): (String) -> Response = { request ->
    next(request).let {
        if ((accept ?: "").contains("gzip", true)) {
            Response(it.status + 1)
        } else {
            it
        }
    }
}

fun main() {
    println(tap({ Response(it.length) }) { println(it.status) }("ab").status)
    println(gzip({ Response(it.length) }, "gzip")("abc").status)
}
