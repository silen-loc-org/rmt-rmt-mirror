import java.time.Clock

object ResponseFilters {
    class ReportRouteLatency(private val clock: Clock) {
        val now: () -> java.time.Instant = clock::instant
    }
}

fun main() {
    println(ResponseFilters.ReportRouteLatency(Clock.systemUTC()).now() != null)
}
