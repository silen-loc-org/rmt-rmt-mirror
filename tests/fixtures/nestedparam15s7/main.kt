import java.net.http.HttpHeaders

fun pairs(headers: HttpHeaders) = headers.map()
    .map { entry ->
        entry.value
            .map { entry.key to it }
    }
    .flatten()

fun local(m: Map<String, List<String>>) = m
    .map { entry ->
        entry.value
            .map { entry.key to it }
    }
    .flatten()

fun main() {
    println(local(mapOf("a" to listOf("b"))))
}
