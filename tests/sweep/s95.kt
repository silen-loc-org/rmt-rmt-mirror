fun main() { val xs = (1..10).toList(); println(xs.chunked(3)); println(xs.windowed(2).size); println(xs.take(2) + xs.takeLast(2)); println(xs.distinct().size) }
