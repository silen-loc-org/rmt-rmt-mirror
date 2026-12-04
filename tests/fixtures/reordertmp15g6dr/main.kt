package p

import java.time.Duration
import java.time.Instant

class T(val a: String, val d: Duration, val s: Instant)
fun f(s: Instant, e: Instant) = T(a = "x", s = s, d = Duration.between(s, e))
fun g(a: String, d: Duration, s: Instant) = a
fun h(s: Instant, e: Instant) = g(a = "x", s = s, d = Duration.between(s, e))
fun k(s: Instant, e: Instant, f: (T) -> Unit) = "y".apply { f(T(a = this, s = s, d = Duration.between(s, e))) }
class U(val a: String, val d: Duration, val m: Map<String, String> = emptyMap(), val s: Instant)
fun m(s: Instant, e: Instant) = U(a = "x", s = s, d = Duration.between(s, e))
data class HT(val request: String, val response: String, val duration: Duration, val labels: Map<String, String> = emptyMap(), val start: Instant)

fun r(timeSource: () -> Instant, labeler: (HT) -> HT, recordFn: (HT) -> Unit, next: (String) -> String): (String) -> String = { request ->
    timeSource().let { start ->
        next(request).apply {
            recordFn(labeler(HT(
                request = request,
                response = this,
                start = start,
                duration = Duration.between(start, timeSource())
            )))
        }
    }
}
