# Even Reflection Construction

For even degrees, we can construct polynomials with many rational
preperiodic points by exploiting reflection symmetry. This gives
a construction closely related to ideal Prouhet–Tarry–Escott (PTE)
solutions, but with slightly weaker arithmetic requirements.

## Construction

Let $d$ be even and let $A=\{a_1,\ldots,a_d\}$ be a set of nonzero
rational numbers with distinct absolute values, satisfying

$$
\sum_{i=1}^{d} a_i^k=0
\qquad(k=1,3,5,\ldots,d-3).
$$

Define

$$
P_A(x)=\prod_{i=1}^{d}(x-a_i).
$$

By Newton's identities, all odd coefficients of $P_A$ vanish
except possibly the linear coefficient. We can therefore write

$$
P_A(x)=Q(x^2)-Kx.
$$

The distinct absolute values ensure that $K\neq 0$, since
otherwise $P_A$ would be even and its roots would occur in
opposite pairs.

Now define

$$
f(x)=x+\frac{P_A(x)}{K}=\frac{Q(x^2)}{K}.
$$

By construction, every element of $A$ is a fixed point of $f$.
Moreover, since $f$ is even,

$$
f(-a_i)=f(a_i)=a_i.
$$

We therefore obtain:

- $d$ finite rational fixed points;
- $d$ distinct rational points of exact preperiod one;
- the fixed point at infinity.

This gives at least $2d+1$ rational preperiodic points, with
the maximum possible number of finite fixed points.

Additional rational preperiodic points may occur.

## Relationship with ideal PTE solutions

An ideal PTE solution of size $d$ consists of two distinct
sets $A$ and $B$, each of cardinality $d$, satisfying

$$
\sum_{a\in A}a^k=\sum_{b\in B}b^k
\qquad(k=1,\ldots,d-1).
$$

In our construction, we take $B=-A$. Agreement in the even
powers is automatic, and we only require agreement in the
odd powers through $d-3$.

Thus $A$ and $-A$ agree in their power sums through degree
$d-2$, rather than degree $d-1$ as required for an ideal
PTE solution.

Equivalently, we replace the usual ideal PTE polynomial
identity, in which the difference is constant, with

$$
P_A(x)-P_{-A}(x)=-2Kx.
$$

Removing the highest-degree power sum equation makes the
arithmetic problem somewhat less demanding, although the
reflection requirement restricts the form of the solutions.

In degree 12, for example, it is sufficient to find two
sets of six positive rational numbers agreeing in their
sums of first, third, fifth, seventh and ninth powers.
Agreement in the eleventh powers is not required.

We have obtained examples in every even degree from 2
through 12. In degrees 10 and 12, the construction matches
our current best known totals of rational preperiodic points.

## Examples

The following functional graphs have been verified using
`adyn`.

### Degree 2

![Degree 2 reflected fixed-point construction](../figures/reflect_d2.svg)

### Degree 4

![Degree 4 reflected fixed-point construction](../figures/reflect_d4.svg)

### Degree 6

![Degree 6 reflected fixed-point construction](../figures/reflect_d6.svg)

### Degree 8

![Degree 8 reflected fixed-point construction](../figures/reflect_d8.svg)

### Degree 10

![Degree 10 reflected fixed-point construction](../figures/reflect_d10.svg)

### Degree 12

![Degree 12 reflected fixed-point construction](../figures/reflect_d12.svg)
