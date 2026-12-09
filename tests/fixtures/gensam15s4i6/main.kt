import java.util.concurrent.CompletableFuture
import java.util.stream.Collectors

fun staticGeneric(): Int {
    val f = CompletableFuture.supplyAsync { 1 }
    return f.get()
}

fun comparingStatic(): Int {
    val c = java.util.Comparator.comparing<String, Int> { s -> s.length }
    return c.compare("a", "bb")
}

fun collectToMap(): Int {
    val m = java.util.Arrays.stream(arrayOf("a", "bb")).collect(Collectors.toMap({ s -> s }, { s -> s.length }))
    return m.size
}

fun main() {
    println(staticGeneric())
    println(comparingStatic())
    println(collectToMap())
}
